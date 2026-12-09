fun main() {
    val a = Array(2) {
        val y = it
        println(y)
        println(y + 1)
    }
    println(a.size)
}
