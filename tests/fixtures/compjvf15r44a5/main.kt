class Outer {
    companion object {
        @JvmField
        var raw = 4
        @JvmField
        val fixed = "f"
    }
}

fun main() {
    Outer.raw++
    println(Outer.raw)
    val x = Outer.raw++
    println(x)
    Outer.raw = 9
    Outer.raw += 3
    println(Outer.raw)
    println(Outer.fixed)
}
