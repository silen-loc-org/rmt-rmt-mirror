class Outer {
    companion object {
        @JvmStatic
        var name: String = "a"

        @JvmStatic
        val label: String = "b"

        @JvmStatic
        var maybe: String? = null

        @JvmStatic
        var big: Long = 5L
    }
}

fun main() {
    Outer.name = "c"
    println(Outer.name + Outer.label)
    println(Outer.maybe)
    Outer.big = 9L
    println(Outer.big)
}
