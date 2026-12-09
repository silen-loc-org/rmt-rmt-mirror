class Outer {
    companion object {
        var s: List<String> = emptyList()
        var m: Map<String, Int>? = null
        var b: Array<Int>? = null
    }
}

fun main() {
    Outer.s = listOf("a")
    println(Outer.s)
    Outer.m = mapOf("x" to 1)
    println(Outer.m)
    Outer.b = arrayOf(1, 2)
    println(Outer.b?.size)
}
