fun odds(n: Int): Int {
    var count = 0
    var i = 0
    while (i < n) {
        i = i + 1
        if (i == 2) {
            continue
        }
        count = count + 1
    }
    return count
}

fun skips(n: Int) {
    for (k in 1..n) {
        if (k == 2) {
            continue
        }
        println(k)
    }
}

fun main() {
    println(odds(5))
    skips(3)
}
