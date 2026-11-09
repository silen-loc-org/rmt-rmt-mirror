fun label(name: String, n: Int) {
    val greeting = name
    for (k in 1..n) {
        println(greeting)
    }
}

fun first(n: Int): Int {
    var found = 0
    for (k in 1..n) {
        if (k == 3) {
            found = k
            break
        }
    }
    return found
}

fun main() {
    label("x", 2)
    println(first(5))
}
