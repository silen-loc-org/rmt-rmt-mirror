class Outer {
    companion object {
        @JvmStatic
        internal var q: Int = 1

        @JvmStatic
        internal val label: String = "b"

        @JvmStatic
        internal var maybe: String? = null
    }
}

fun main() {
    Outer.q = 3
    println(Outer.q)
    println(Outer.label)
    Outer.maybe = "x"
    println(Outer.maybe)
}
