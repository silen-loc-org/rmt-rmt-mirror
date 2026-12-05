fun f(): String? = null
fun g(m: Map<String, String>): String? = m["a"]
fun p1(): String = f() ?: error("c")
fun p2(m: Map<String, String>): String = m["a"] ?: error("c")
fun p3(m: Map<String, String>): String = g(m) ?: error("c")
fun p4(): String = System.getProperty("x") ?: error("c")
fun p5(m: HashMap<String, String>): String = m["a"] ?: error("c")
fun cq1(m: Map<String, String>): Int = (m["a"] ?: error("c")).length
fun cq2(m: Map<String, String>): Int {
    val x = m["a"] ?: error("c")
    return x.length
}
fun cq3(): Int = (f() ?: error("c")).length
fun cq4(s: String?): Int = (s ?: error("c")).length
fun cq5(m: Map<String, String>) {
    println(m["a"] ?: error("c"))
}
class H(val v: String?)
interface I { val w: String? }
fun q6(x: H): Int = (x.v ?: error("c")).length
fun q7(x: Any): Int = when (x) {
    is H -> (x.v ?: error("c")).length
    else -> 0
}
fun q8(x: I): Int = (x.w ?: error("c")).length
fun q9(x: Any): Int = when (x) {
    is H -> x.v?.length ?: error("c")
    else -> 0
}
fun r1(m: Map<String, String>): Int {
    println(1)
    val x = m["a"] ?: error("c")
    return x.length
}
fun r2(m: Map<String, String>, b: Boolean): Int {
    if (b) {
        val x = m["a"] ?: error("c")
        return x.length
    }
    return 0
}
fun r3(s: String?, b: Boolean): Int {
    if (b) {
        val x = s ?: error("c")
        return x.length
    }
    return 0
}
