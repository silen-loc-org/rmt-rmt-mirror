fun pick(n: Int): Int {
    if (n > 2) {
        return 1
    }
    return 0
}

fun main() {
    println(pick(3))
    println(pick(1))
}
