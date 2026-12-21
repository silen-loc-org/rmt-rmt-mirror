fun main() {
    for (c in Character.toChars(66)) println(c)
    val b = Character.toChars(66)
    for (c in b) println(c)
    var sum = 0
    for (x in java.util.Arrays.copyOf(intArrayOf(1, 2), 3)) sum += x
    println(sum)
}
