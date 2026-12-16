fun main() {
    val m: MutableMap<String, Any?> = mutableMapOf("n" to 1)
    var n: Int by m
    println(n)
    n = 3
    println(n)
    println(m["n"])
}
