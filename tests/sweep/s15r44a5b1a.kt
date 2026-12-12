// Row 15r44a5b1a: `@JvmStatic` on `internal` companion properties (`getQ$main`, `setQ$main`, the
// `getQ$main$annotations`). Each access goes through the outer class's forwarders.
class Box {
    companion object {
        @JvmStatic
        internal var q: Int = 1

        @JvmStatic
        internal val label: String = "box"

        @JvmStatic
        internal var big: Long = 5L

        @JvmStatic
        internal var note: String? = null

        fun bump(): Int {
            q += 2
            return q
        }
    }
}

fun main() {
    Box.q = 3
    println(Box.q)
    println(Box.label)
    Box.big = Box.big * 2
    println(Box.big)
    Box.note = "n"
    println(Box.note)
    println(Box.bump())
    println(Box.q++)
    println(++Box.q)
}
