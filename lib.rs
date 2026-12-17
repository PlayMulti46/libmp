//====================================================
//LibMP
//Version: 0.1.0
//Library for: Python (import libmp)
//Written in: Rust (ffmpeg-next, rodio)
//making date: 17/10/2026
//Copyright is Written in below - 
//GNU LESSER GENERAL PUBLIC LICENSE

//Version 2.1, February 1999

//Copyright (C) 2026 PlayMulti46 <playmulti844@gmail.com>

//This library is free software; you can redistribute it and/or modify it 
//under the terms of the GNU Lesser General Public License as published by 
//the Free Software Foundation; either version 2.1 of the License, or (at 
//your option) any later version.

//This library is distributed in the hope that it will be useful, but WITHOUT 
//ANY WARRANTY; without even the implied warranty of MERCHANTABILITY or 
//FITNESS FOR A PARTICULAR PURPOSE. See the GNU Lesser General Public License 
//for more details.
//====================================================
use pyo3::prelude::*;
use ffmpeg_next as ffmpeg;
use rodio::{OutputStream, Sink, buffer::SamplesBuffer};
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::thread;

#[derive(Debug, Clone, Copy, PartialEq)]
enum PlaybackState {
    Stopped,
    Playing,
    Paused,
}

#[pyclass(unsendable)]
pub struct LibMP {
    playlist: Arc<Mutex<Vec<String>>>,
    current_index: Arc<Mutex<usize>>,
    sink: Arc<Mutex<Sink>>,
    _stream: OutputStream,
    state: Arc<Mutex<PlaybackState>>,
    volume: Arc<Mutex<f32>>,
    current_position: Arc<Mutex<u64>>, 
    total_duration: Arc<Mutex<u64>>,   
}

#[pymethods]
impl LibMP {
    #[new]
    fn new() -> Self {
        ffmpeg::init().unwrap();
        
        let (stream, stream_handle) = OutputStream::try_default().unwrap();
        let sink = Sink::try_new(&stream_handle).unwrap();
        
        LibMP {
            playlist: Arc::new(Mutex::new(Vec::new())),
            current_index: Arc::new(Mutex::new(0)),
            sink: Arc::new(Mutex::new(sink)),
            _stream: stream,
            state: Arc::new(Mutex::new(PlaybackState::Stopped)),
            volume: Arc::new(Mutex::new(0.5)),
            current_position: Arc::new(Mutex::new(0)),
            total_duration: Arc::new(Mutex::new(0)),
        }
    }

    fn load_playlist(&mut self, files: Vec<String>) -> PyResult<String> {
        let mut playlist = self.playlist.lock().unwrap();
        *playlist = files;
        *self.current_index.lock().unwrap() = 0;
        *self.state.lock().unwrap() = PlaybackState::Stopped;
        *self.current_position.lock().unwrap() = 0;
        *self.total_duration.lock().unwrap() = 0;
        self.sink.lock().unwrap().clear();
        Ok(format!("Success: Loaded {} tracks", playlist.len()))
    }

    // Add a single track to the playlist
    fn add_track(&mut self, file_path: String) -> PyResult<String> {
        let mut playlist = self.playlist.lock().unwrap();
        playlist.push(file_path);
        Ok(format!("Success: Track added. Total tracks: {}", playlist.len()))
    }

    // Remove a track from the playlist by index
    fn remove_track(&mut self, index: usize) -> PyResult<String> {
        let mut playlist = self.playlist.lock().unwrap();
        if index >= playlist.len() {
            return Ok(String::from("Error: Index out of bounds"));
        }

        let mut current_idx = self.current_index.lock().unwrap();
        playlist.remove(index);

        if playlist.is_empty() {
            drop(playlist);
            drop(current_idx);
            self.stop()?;
            return Ok(String::from("Success: Track removed. Playlist is now empty."));
        }

        // Adjust current_index if the removed track was before or at the current index
        if index < *current_idx {
            *current_idx -= 1;
        } else if index == *current_idx && *current_idx >= playlist.len() {
            *current_idx = playlist.len() - 1;
        }

        Ok(format!("Success: Track removed. Remaining tracks: {}", playlist.len()))
    }
    fn play(&mut self) -> PyResult<String> {
        let mut state = self.state.lock().unwrap();
        let sink = self.sink.lock().unwrap();

        if *state == PlaybackState::Paused {
            sink.play();
            *state = PlaybackState::Playing;
            return Ok(String::from("Success: Resumed"));
        }

        let playlist = self.playlist.lock().unwrap();
        if playlist.is_empty() {
            return Ok(String::from("Error: Playlist is empty"));
        }

        let current_index = *self.current_index.lock().unwrap();
        if current_index >= playlist.len() {
            return Ok(String::from("Error: Index out of bounds"));
        }

        let file_path_str = playlist[current_index].clone();
        let file_path = Path::new(&file_path_str).to_owned();
        
        let sink_clone = Arc::clone(&self.sink);
        let state_clone = Arc::clone(&self.state);
        let vol_clone = Arc::clone(&self.volume);
        let pos_clone = Arc::clone(&self.current_position);
        let dur_clone = Arc::clone(&self.total_duration);
        let playlist_clone = Arc::clone(&self.playlist);
        let index_clone = Arc::clone(&self.current_index);

        *state = PlaybackState::Playing;
        *self.current_position.lock().unwrap() = 0; 
        sink.clear();
        sink.play();

        // Background thread to decode audio and stream to Rodio
        thread::spawn(move || {
            let mut normal_exit = false;
            if let Ok(mut ictx) = ffmpeg::format::input(&file_path) {
                let duration = ictx.duration();
                if duration > 0 {
                    *dur_clone.lock().unwrap() = (duration / 1_000_000) as u64;
                }

                if let Some(stream) = ictx.streams().best(ffmpeg::media::Type::Audio) {
                    let audio_stream_index = stream.index();
                    let time_base = stream.time_base();
                    if let Ok(context) = ffmpeg::codec::context::Context::from_parameters(stream.parameters()) {
                        if let Ok(mut decoder) = context.decoder().audio() {
                            let sample_rate = decoder.rate();
                            let channels = decoder.channels();
                            
                            {
                                let s = sink_clone.lock().unwrap();
                                s.set_volume(*vol_clone.lock().unwrap());
                            }

                            if let Ok(mut resampler) = ffmpeg::software::resampling::context::Context::get(
                                decoder.format(),
                                decoder.channel_layout(),
                                decoder.rate(),
                                ffmpeg::util::format::sample::Sample::F32(ffmpeg::util::format::sample::Type::Packed),
                                decoder.channel_layout(),
                                decoder.rate(),
                            ) {
                                for (stream, packet) in ictx.packets() {
                                    if *state_clone.lock().unwrap() == PlaybackState::Stopped {
                                        break;
                                    }

                                    if stream.index() == audio_stream_index {
                                        if let Some(pts) = packet.pts() {
                                            let seconds = pts as f64 * f64::from(time_base.0) / f64::from(time_base.1);
                                            *pos_clone.lock().unwrap() = seconds as u64;
                                        }

                                        if decoder.send_packet(&packet).is_ok() {
                                            let mut frame = ffmpeg::util::frame::Audio::empty();
                                            while decoder.receive_frame(&mut frame).is_ok() {
                                                let mut resampled = ffmpeg::util::frame::Audio::empty();
                                                if resampler.run(&frame, &mut resampled).is_ok() {
                                                    let data = resampled.data(0);
                                                    let total_samples = resampled.samples() * channels as usize;
                                                    if !data.is_empty() && total_samples > 0 {
                                                        let pcm_samples: Vec<f32> = unsafe {
                                                            std::slice::from_raw_parts(
                                                                data.as_ptr() as *const f32,
                                                                total_samples,
                                                            )
                                                        }.to_vec();

                                                        if !pcm_samples.is_empty() {
                                                            let buffer = SamplesBuffer::new(channels as u16, sample_rate, pcm_samples);
                                                            sink_clone.lock().unwrap().append(buffer);
                                                        }
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                                normal_exit = true;
                            }
                        }
                    }
                }
            }

            // Handle track completion and auto-advance
            let mut current_state = state_clone.lock().unwrap();
            if *current_state == PlaybackState::Playing {
                *current_state = PlaybackState::Stopped;
                
                if normal_exit {
                    let mut idx = index_clone.lock().unwrap();
                    let list = playlist_clone.lock().unwrap();
                    if *idx + 1 < list.len() {
                        *idx += 1;
                    }
                }
            }
        });

        Ok(String::from("Success: Started playback"))
    }
    fn pause(&mut self) -> PyResult<String> {
        let mut state = self.state.lock().unwrap();
        if *state == PlaybackState::Playing {
            self.sink.lock().unwrap().pause();
            *state = PlaybackState::Paused;
            Ok(String::from("Success: Paused"))
        } else {
            Ok(String::from("Notification: Player is not playing"))
        }
    }

    fn stop(&mut self) -> PyResult<String> {
        let mut state = self.state.lock().unwrap();
        *state = PlaybackState::Stopped;
        self.sink.lock().unwrap().stop();
        self.sink.lock().unwrap().clear();
        *self.current_position.lock().unwrap() = 0;
        *self.total_duration.lock().unwrap() = 0;
        Ok(String::from("Success: Stopped"))
    }

    fn set_volume(&mut self, vol: f32) -> PyResult<String> {
        let mut volume = self.volume.lock().unwrap();
        *volume = vol.clamp(0.0, 1.0);
        self.sink.lock().unwrap().set_volume(*volume);
        Ok(format!("Success: Volume set to {}", *volume))
    }

    fn get_position(&self) -> PyResult<u64> {
        Ok(*self.current_position.lock().unwrap())
    }

    fn get_duration(&self) -> PyResult<u64> {
        Ok(*self.total_duration.lock().unwrap())
    }

    fn next(&mut self) -> PyResult<String> {
        let mut idx = self.current_index.lock().unwrap();
        let playlist = self.playlist.lock().unwrap();
        if *idx + 1 < playlist.len() {
            *idx += 1;
            drop(idx);
            drop(playlist);
            self.stop()?;
            self.play()
        } else {
            Ok(String::from("Notification: Already at the end of the playlist"))
        }
    }

    fn previous(&mut self) -> PyResult<String> {
        let mut idx = self.current_index.lock().unwrap();
        if *idx > 0 {
            *idx -= 1;
            drop(idx);
            self.stop()?;
            self.play()
        } else {
            Ok(String::from("Notification: Already at the beginning of the playlist"))
        }
    }
}

#[pymodule]
fn libmp(_py: Python, m: &PyModule) -> PyResult<()> {
    m.add_class::<LibMP>()?;
    Ok(())
}
