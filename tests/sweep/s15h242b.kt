fun firstChar(): Char = Character.toChars(66)[0]

fun bump(): String {
    val a = Character.toChars(67)
    a[0] = 'x'
    a[1]++
    return "${a[0]}${a[1]}${a.size}"
}

fun bytes(): Int {
    val b = java.util.Base64.getDecoder().decode("YWJj")
    return b[0] + b.size
}

fun main() {
    println(firstChar())
    println(bump())
    println(bytes())
    println("abc".toCharArray()[2])
    println("abc".toByteArray()[1])
    println(java.util.Arrays.copyOf(intArrayOf(4, 5), 3)[1])
    println(java.util.Arrays.copyOf(Character.toChars(68), 3)[2].code)
    var sum = 0
    for (c in Character.toChars(66)) sum += c.code
    println(sum)
    for (x in java.util.Arrays.copyOf(intArrayOf(1, 2), 3)) sum += x
    println(sum)
}
