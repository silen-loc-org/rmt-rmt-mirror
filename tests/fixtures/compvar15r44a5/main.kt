class Outer {
    companion object {
        var n = 0
        var m = 5
        var s: String? = null
        var label: String = "a"
        val name = "x"
        private var count = 0
    }
}

fun main() {
    Outer.n = 5
    println(Outer.n)
    Outer.m = Outer.m + 2
    println(Outer.m)
    Outer.s = "set"
    println(Outer.s)
    Outer.label = "b"
    println(Outer.label + Outer.name)
}
