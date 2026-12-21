fun main() {
    second()
    val o = object {
        @JvmField val x = 1
        @JvmField var y = 2
    }
    o.y = 3
    println(o.x + o.y)
}

fun second() {
    val o = object {
        @JvmField val k = 5
        @JvmField var s: String = "a"
        fun t() = k + s.length
    }
    o.s = "bcd"
    println(o.k + o.t())
}
