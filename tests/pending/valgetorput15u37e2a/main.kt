fun main() {
    val m = HashMap<String, Int>()
    val v = m.getOrPut("x") { 3 }
    println(v)
}
