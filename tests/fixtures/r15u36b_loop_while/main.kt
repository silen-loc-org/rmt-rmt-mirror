fun main() {
    var acc: Int? = null
    var i = 0
    while (i < 3) {
        acc = (acc ?: 0) + i
        i++
    }
    println(acc)
}
