// Row 15r45a: a `for` over an IntRange value, and over `reversed()` of an `until`.
fun squares(n: Int): Int {
    val r = 0..n
    var sum = 0
    for (i in r) {
        if (i == 2) continue
        sum += i * i
    }
    return sum
}

fun countDown(n: Int) {
    for (i in (0 until n).reversed()) {
        if (i == 0) break
        print(i)
        print(" ")
    }
    println("")
}

fun pairs(n: Int): Int {
    val r = 1 until n
    var count = 0
    for (i in r) {
        for (j in r) {
            if (j > i) break
            count += 1
        }
    }
    return count
}

fun main() {
    println(squares(5))
    countDown(4)
    println(pairs(4))
}
