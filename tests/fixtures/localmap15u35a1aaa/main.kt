fun fill(m: MutableMap<String, Any?>) {
    var s: String by m
    s = "x"
    println(s)
}

fun main() {
    val m: MutableMap<String, Any?> = mutableMapOf("s" to "a", "b" to true, "d" to 1.5, "c" to 'x', "f" to 2.5f, "y" to 3.toByte(), "h" to 4.toShort(), "o" to 5)
    var s: String by m
    s = "x"
    println(s)
    var flag: Boolean by m
    flag = false
    println(flag)
    var d: Double by m
    d = 2.25
    println(d)
    var c: Char by m
    c = 'q'
    println(c)
    var f: Float by m
    f = 0.5f
    println(f)
    var y: Byte by m
    y = 7
    println(y)
    var h: Short by m
    h = 9
    println(h)
    var o: Any? by m
    o = "any"
    println(o)
    println(m["s"])
    println(m["d"])
    fill(m)
    println(m["s"])
}
