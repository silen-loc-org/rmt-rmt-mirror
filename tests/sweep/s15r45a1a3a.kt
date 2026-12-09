// Row 15r45a1a3: reversed Char and Long progressions, and downTo with a Char or a Long.
fun reversedChars() {
    for (ch in ('a'..'e').reversed()) {
        print(ch)
    }
    println("")
}

fun reversedLong(n: Long): Long {
    var total = 0L
    for (i in (0L..n).reversed()) {
        if (i == 2L) continue
        total += i
    }
    return total
}

fun downToChars() {
    for (ch in 'e' downTo 'a') {
        print(ch)
    }
    println("")
}

fun downToLongStep() {
    for (i in 10L downTo 0L step 3) {
        print(i)
        print(" ")
    }
    println("")
}

fun main() {
    reversedChars()
    println(reversedLong(4L))
    downToChars()
    downToLongStep()
}
