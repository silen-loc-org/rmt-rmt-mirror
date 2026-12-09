class Outer {
    internal companion object {
        var n = 1
        val k = 5
        fun get2(): Int = n + k
    }
}

fun main() {
    println(Outer.n)
    Outer.n = 4
    println(Outer.get2())
}
