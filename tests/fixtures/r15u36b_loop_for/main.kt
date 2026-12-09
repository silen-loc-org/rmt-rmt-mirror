fun main() {
    var acc: Int? = null
    for (v in listOf(3, 4, 5)) {
        acc = (acc ?: 0) + v
    }
    println(acc)
}
