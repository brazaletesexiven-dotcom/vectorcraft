# Experimental compact print window

Based on the approved local RISO 0.27.0 source. Sections, preview and paired controls use the existing project widgets; native driver setup remains accessible in the footer. The outer window has a preferred size bounded by the viewport and retains user resizing. Changing categories scrolls the selected body without fitting the outer window to its contents.

The regression test visits every category and checks unchanged dialog bounds without sending jobs. Existing field-name checks remain enabled, including custom paper and tiling fields. The driver backend, paper negotiation and approved portable remain unchanged.

Shared revision is a local descendant of the approved paper fix; all shared pins move together. It is available in the local Cargo git cache, with no GitHub publication. Experimental builds must use VC_CANDIDATE_LIBRARY and the maintained local build helper.
