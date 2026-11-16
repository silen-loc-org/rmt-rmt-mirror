fun f(m: Map<String, String>): Double = m["q"]?.toDouble() ?: 1.0

fun g(m: Map<String, String>): Int = m["q"]?.length ?: 2

fun main(args: Array<String>) {
    val m = HashMap<String, String>()
    println(f(m))
    println(g(m))
}
