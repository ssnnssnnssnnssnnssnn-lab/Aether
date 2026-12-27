import ghidra.app.script.GhidraScript;
import ghidra.program.model.listing.Data;
import ghidra.program.model.listing.Listing;

public class ScanLayoutStrings extends GhidraScript {
    @Override
    public void run() throws Exception {
        String[] needles = {
            "--custom-guild-sidebar-width",
            "--custom-guild-list-width",
            "--custom-member-list-width",
            "--custom-channel-header-height",
            "--custom-channel-textarea-text-area-height",
            "--guildbar-avatar-size",
            "--chat-avatar-size",
            "transition:background-color",
            "transition: box-shadow",
            "cubic-bezier("
        };
        int hits = 0;
        Listing listing = currentProgram.getListing();
        for (Data d : listing.getDefinedData(true)) {
            if (!d.hasStringValue()) continue;
            Object v = d.getValue();
            if (v == null) continue;
            String s = v.toString();
            for (String n : needles) {
                if (s.contains(n)) {
                    hits++;
                    println("HIT " + d.getAddress() + " " + n);
                }
            }
        }
        println("SCAN_DONE native_layout_string_hits=" + hits);
    }
}
