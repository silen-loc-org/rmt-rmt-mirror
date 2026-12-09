import java.util.HashMap

fun capture(): Int {
    val m = HashMap<String, Int>()
    var total = 0
    m.forEach { k, v -> total += v }
    return total
}

fun main() {
    println(capture())
}
