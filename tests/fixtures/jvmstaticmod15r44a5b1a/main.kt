class Outer {
    companion object {
        @JvmStatic
        internal var q: Int = 1

        @JvmStatic
        internal val label: String = "b"
    }
}

fun main() {
    Outer.q = Outer.q + 4
    println(Outer.q)
    println(Outer.label)
}
