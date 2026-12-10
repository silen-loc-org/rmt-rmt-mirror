fun main() {
    var k = 0
    val x = 2
    when (x) {
        1 -> k++
        2 -> println("two")
        else -> k = 5
    }
    println(k)
    var j = 0
    when (x) {
        1 -> j++
        else -> j++
    }
    println(j)
}
