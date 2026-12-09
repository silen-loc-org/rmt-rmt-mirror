fun sumArr(xs: IntArray): Int { var s = 0; for (x in xs) s += x; println(s); return s }
fun sumRange(): Int { var s = 0; for (x in 1..3) s += x; println(s); return s }
fun sumLong(): Long { var t = 0L; for (i in 1..1000) t += i; return t }
fun charCode() { val c = 'a'; println(c + 2); println('z' - c); println(c.code) }
fun readOne(): Int { val n = java.io.StringReader("hello").use { it.read() }; return n }
fun counts() { var c = 'a'; while (c < 'e') { print(c); c++ }; println("") }
fun loopExit(xs: List<String>) { for (x in xs) print(x); println("") }
fun main() { println(sumArr(intArrayOf(3, 1, 2))); println(sumRange()); println(sumLong()); charCode(); println(readOne()); counts(); loopExit(listOf("a", "b")) }
