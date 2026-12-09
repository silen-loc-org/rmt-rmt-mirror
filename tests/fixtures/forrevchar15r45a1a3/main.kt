// Row 15r45a1a3: a reversed Char or Long progression, and a downTo over Char or Long with a step.
fun reversedChars() {
    for (ch in ('a'..'e').reversed()) print(ch)
    println("")
}

fun reversedLong(n: Long) {
    for (i in (0L..n).reversed()) print(i)
    println("")
}

fun downToChars() {
    for (ch in 'e' downTo 'a') print(ch)
    println("")
}

fun downToLongStep() {
    for (i in 10L downTo 0L step 3) print(i)
    println("")
}

fun main() {
    reversedChars()
    reversedLong(4L)
    downToChars()
    downToLongStep()
}
