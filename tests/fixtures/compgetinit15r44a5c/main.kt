class Outer {
    companion object {
        val n = 1
            get() = field + 1
        private val q: Int
            get() = 7
        var w = 2
            get() = field * 10
        private var z = 3
            get() = field + 100
        val r: Int get() = q + n
        fun show(): Int = q + n + z
    }
}

fun main() {
    println(Outer.n)
    println(Outer.show())
    println(Outer.r)
    println(Outer.w)
    Outer.w = 4
    println(Outer.w)
}
