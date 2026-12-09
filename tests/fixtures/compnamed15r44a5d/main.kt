class Outer {
    companion object Factory {
        var n = 1
        val base = 3
        fun make(): Int = n + base
    }
}

fun main() {
    println(Outer.n)
    Outer.n = 5
    println(Outer.Factory.make())
    println(Outer.base)
    Outer.Factory.n++
    println(Outer.n)
}
