fun pick(): Int {
    val o = object {
        @JvmField val x = 1
        @JvmField var y = 2
        fun sum() = x + y
    }
    o.y = 5
    o.y++
    return o.sum() + o.x
}

fun text(): String {
    val o = object {
        @JvmField val k = 5
        @JvmField var s: String = "a"
        fun t() = k + s.length
    }
    o.s = "bcd"
    return "${o.k}:${o.t()}:${o.s}"
}

fun main() {
    println(pick())
    println(text())
}
