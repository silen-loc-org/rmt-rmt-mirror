import java.util.HashMap

fun longs() {
    val m = HashMap<String, Long>()
    m.forEach { k, v -> println(v) }
}

fun bools() {
    val m = HashMap<String, Boolean>()
    m.forEach { k, v -> println(v) }
}

fun main() {
    longs()
    bools()
}
