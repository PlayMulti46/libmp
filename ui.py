# ====================================================
# LibMP CustomTkinter GUI
# Version: 0.1.0
# License: GNU LGPL v2.1
# ====================================================

import customtkinter as ctk
from tkinter import filedialog
import libmp
import threading
import time

ctk.set_appearance_mode("System")
ctk.set_default_color_theme("blue")

class MusicPlayerUI(ctk.CTk):
    def __init__(self):
        super().__init__()

        # LibMP Engine Initialize
        self.player = libmp.LibMP()

        # Window Setup
        self.title("LibMP Universal Audio Player")
        self.geometry("500x350")
        self.resizable(False, False)

        # UI Components
        self.create_widgets()

        # Background Tracker Thread for Progress Bar
        self.is_running = True
        self.update_thread = threading.Thread(target=self.update_progress, daemon=True)
        self.update_thread.start()

    def create_widgets(self):
        # Title Label
        self.lbl_title = ctk.CTkLabel(self, text="LibMP Player", font=("Arial", 20, "bold"))
        self.lbl_title.pack(pady=15)

        # Status / Track Info
        self.lbl_status = ctk.CTkLabel(self, text="No track selected", font=("Arial", 12))
        self.lbl_status.pack(pady=5)

        # Progress Slider
        self.slider_progress = ctk.CTkSlider(self, from_=0, to=100)
        self.slider_progress.set(0)
        self.slider_progress.pack(fill="x", padx=30, pady=10)

        # Time Label
        self.lbl_time = ctk.CTkLabel(self, text="00:00 / 00:00", font=("Arial", 10))
        self.lbl_time.pack(pady=2)

        # Control Buttons Frame
        frame_controls = ctk.CTkFrame(self)
        frame_controls.pack(pady=15)

        self.btn_prev = ctk.CTkButton(frame_controls, text="⏮ Prev", width=70, command=self.prev_track)
        self.btn_prev.grid(row=0, column=0, padx=5)

        self.btn_play = ctk.CTkButton(frame_controls, text="▶ Play", width=70, command=self.play_track)
        self.btn_play.grid(row=0, column=1, padx=5)

        self.btn_pause = ctk.CTkButton(frame_controls, text="⏸ Pause", width=70, command=self.pause_track)
        self.btn_pause.grid(row=0, column=2, padx=5)

        self.btn_stop = ctk.CTkButton(frame_controls, text="⏹ Stop", width=70, command=self.stop_track)
        self.btn_stop.grid(row=0, column=3, padx=5)

        self.btn_next = ctk.CTkButton(frame_controls, text="⏭ Next", width=70, command=self.next_track)
        self.btn_next.grid(row=0, column=4, padx=5)

        # Add Track & Volume Frame
        frame_bottom = ctk.CTkFrame(self)
        frame_bottom.pack(fill="x", padx=30, pady=10)

        self.btn_add = ctk.CTkButton(frame_bottom, text=" Add File", command=self.add_file)
        self.btn_add.pack(side="left", padx=10, pady=5)

        self.slider_vol = ctk.CTkSlider(frame_bottom, from_=0.0, to=1.0, command=self.change_volume)
        self.slider_vol.set(0.5)
        self.slider_vol.pack(side="right", padx=10, pady=5)

    def add_file(self):
        file_path = filedialog.askopenfilename(filetypes=[("Audio Files", "*.mp3 *.wav *.flac *.ogg")])
        if file_path:
            msg = self.player.add_track(file_path)
            self.lbl_status.configure(text=f"Added: {file_path.split('/')[-1]}")

    def play_track(self):
        msg = self.player.play()
        self.lbl_status.configure(text=msg)

    def pause_track(self):
        msg = self.player.pause()
        self.lbl_status.configure(text=msg)

    def stop_track(self):
        msg = self.player.stop()
        self.lbl_status.configure(text=msg)

    def next_track(self):
        msg = self.player.next()
        self.lbl_status.configure(text=msg)

    def prev_track(self):
        msg = self.player.previous()
        self.lbl_status.configure(text=msg)

    def change_volume(self, value):
        self.player.set_volume(float(value))

    def update_progress(self):
        while self.is_running:
            try:
                pos = self.player.get_position()
                dur = self.player.get_duration()
                if dur > 0:
                    self.slider_progress.set((pos / dur) * 100)
                    pos_str = time.strftime('%M:%S', time.gmtime(pos))
                    dur_str = time.strftime('%M:%S', time.gmtime(dur))
                    self.lbl_time.configure(text=f"{pos_str} / {dur_str}")
            except Exception:
                pass
            time.sleep(0.5)

if __name__ == "__main__":
    app = MusicPlayerUI()
    app.mainloop()
