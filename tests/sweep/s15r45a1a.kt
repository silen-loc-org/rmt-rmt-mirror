// Row 15r45a1: a reversed progression with an inclusive last, run on the JVM.
fun squaresDown(n: Int): Int {
    var sum = 0
    for (i in (0..n).reversed()) {
        if (i == 2) continue
        sum += i * i
    }
    return sum
}

fun letters(s: String): String {
    var out = ""
    for (i in s.indices.reversed()) out += s[i]
    return out
}

fun countDown(n: Int) {
    for (i in n downTo 0 step 1) {
        if (i == 0) break
        print(i)
        print(" ")
    }
    println("")
}

fun main() {
    println(squaresDown(5))
    println(letters("Hello"))
    countDown(4)
    for (i in (3..3).reversed()) println(i)
    val items = listOf("a", "b", "c")
    for (i in items.indices.reversed()) println(items[i])
}
