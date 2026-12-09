fun ch(): Char = "ab"[0]
fun eq(): Boolean = "abc".equals("abc")
fun ne(): Boolean = "abc".equals("abd")
fun nul(): Boolean = "abc".equals(null)
fun str(): String = "abc".toString()
fun len(): Int = "x".plus("y").length
fun cat(): String = "x".plus(1).toString()
fun code(): Int = "abc"[1].code
fun main() {
    println(ch())
    println(eq())
    println(ne())
    println(nul())
    println(str())
    println(len())
    println(cat())
    println(code())
    println("x".plus("y") == "xy")
}
