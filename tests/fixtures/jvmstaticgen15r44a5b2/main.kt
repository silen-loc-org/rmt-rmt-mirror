class Outer {
    companion object {
        @JvmStatic
        var s: List<String> = listOf("a")

        @JvmStatic
        val m: Map<String, Int> = mapOf("k" to 1)

        @JvmStatic
        var n: List<String>? = null

        @JvmStatic
        var mm: MutableMap<String, Int> = mutableMapOf()
    }
}

fun main() {
    Outer.s = listOf("b", "c")
    println(Outer.s)
    println(Outer.m)
    Outer.n = listOf("x")
    println(Outer.n)
    Outer.mm["z"] = 3
    println(Outer.mm)
}
