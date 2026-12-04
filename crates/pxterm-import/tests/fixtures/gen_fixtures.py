# Generates tests/fixtures/reference.mxtsessions (CP1252, CRLF).
# All hosts/IPs are synthetic (TEST-NET-1 192.0.2.0/24, example.com).
import os

G2 = "MobaFont%10%0%0%-1%15%236,236,236%30,30,30%180,180,192%0%-1%0%%xterm%-1%0%_Std_Colors_0_%80%24%0%1%-1%<none>%%0%0%-1%-1"

SSH = [
    "0", "192.0.2.10", "22", "testuser", "",
    "-1", "-1", "echo __PTVIRG__start__PTVIRG__ __DBLQUO__hi__DBLQUO__",
    "gw1.example.com__PIPE__gw2.example.com",
    "22__PIPE__2222",
    "gwuser1__PIPE__gwuser2",
    "0", "0", "0",
    "_CurrentDrive_\\keys\\id_rsa",
    "_CurrentDrive_\\keys\\gw1.key__PIPE__",
    "-1", "-1", "0", "3", "proxy.example.com", "8080", "proxyuser",
    "0", "0", "1", "", "0", "", "", "", "0", "-1", "-1", "0", "", "", "0", "",
]

RDP = [
    "4", "192.0.2.20", "3389", "adminuser", "0", "0", "0", "0", "-1", "0", "0",
    "-1", "", "", "", "", "0", "0", "", "-1", "", "-1", "-1", "0", "-1", "0",
    "-1", "0", "0", "0", "0", "",
]

VNC = [
    "5", "192.0.2.30", "5900", "-1", "0", "", "", "", "", "-1", "0", "0", "",
    "0", "", "1080", "", "",
]

SFTP = [
    "7", "192.0.2.40", "22", "sftpuser", "-1", "0", "/upload", "0", "0",
    "_CurrentDrive_\\keys\\sftp.key", "0", "", "1080", "", "",
    "_CurrentDrive_\\localdir", "-1",
]

BROWSER = [
    "11", "https://192.0.2.50:8443",
    "-1", "-1", "-1", "-1", "-1", "-1", "-1",
    "0", "0", "3", "-1", "-1", "0", "-1", "0", "-1", "0", "", "",
]


def line(icon, fields, tail="#0# #-1"):
    return f"#{icon}#{'%'.join(fields)}#{G2}{tail}"


content = "\r\n".join([
    "[Bookmarks]",
    "SubRep=",
    "ImgNum=42",
    "Reference SSH=" + line(109, SSH, "#0#Comment with __DIEZE__tag and Euro \u20AC#-1"),
    "Reference RDP=" + line(91, RDP),
    "",
    "[Bookmarks_1]",
    "SubRep=Servers",
    "ImgNum=41",
    "Reference VNC=" + line(128, VNC),
    "Reference SFTP=" + line(140, SFTP),
    "",
    "[Bookmarks_2]",
    "SubRep=Servers\\Web",
    "ImgNum=41",
    "Reference Browser=" + line(313, BROWSER),
    "",
])

out = os.path.join(os.path.dirname(os.path.abspath(__file__)), "reference.mxtsessions")
with open(out, "wb") as f:
    f.write(content.encode("cp1252"))
print(f"written {out}")
