class Outer {
    companion object {
        @JvmStatic
        private var p = 1
        @JvmStatic
        val r: Int get() = 9
        @JvmStatic
        private val s = "s"
        @JvmStatic
        var t = 5
        fun get(): Int = p + r + t
        fun bump(): Int {
            p++
            t += 2
            return p + t + s.length
        }
    }
}

fun main() {
    println(Outer.r)
    println(Outer.get())
    println(Outer.t)
    Outer.t = 8
    println(Outer.t)
    println(Outer.bump())
}
