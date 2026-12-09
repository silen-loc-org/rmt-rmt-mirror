// Row 15r45a: `indices` of a String, `downTo ... step`, `step 1`, and an IntRange parameter.
fun letters(s: String): Int {
    var count = 0
    for (i in s.indices) {
        count += s.length - i
    }
    return count
}

fun evensDown(n: Int) {
    for (i in n downTo 0 step 2) {
        print(i)
        print(" ")
    }
    println("")
}

fun tens() {
    for (i in 10 downTo 0 step 3) {
        print(i)
        print(" ")
    }
    println("")
}

fun total(r: IntRange): Int {
    var t = 0
    for (k in r) t += k
    return t
}

fun main() {
    println(letters("abc"))
    for (i in "xy".indices) print(i)
    println("")
    evensDown(9)
    tens()
    for (i in 0..4 step 1) print(i)
    println("")
    println(total(3..6))
}
