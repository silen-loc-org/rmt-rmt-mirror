fun main() {
    println(Character.toChars(66)[0])
    val a = Character.toChars(66)
    a[0] = 'x'
    println(a[0])
    println(Character.toChars(66).size)
    println(java.util.Arrays.copyOf(intArrayOf(1), 2)[1])
    println("abc".toCharArray()[0])
    println("abc".toByteArray()[0])
    println(java.util.Base64.getDecoder().decode("YWJj")[1])
    val c = Character.toChars(66)
    c[0]++
    println(c[0])
}
