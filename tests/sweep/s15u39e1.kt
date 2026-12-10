// A value class with computed read-only properties and members that take and return the class.
@JvmInline
value class Header(val raw: Int) {
    val version: Int get() = raw ushr 28
    val length: Int get() = raw and 0xFFFF

    fun withLength(n: Int): Header = Header((raw and 0xFFFF.inv()) or n)
}

fun main() {
    val h = Header(0x2000_0005).withLength(7)
    println(h.version)
    println(h.length)
    println(h.withLength(9).length)
    println(h)
}
