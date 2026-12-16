fun main() {
    val a = runCatching { "abc".codePointAt(1) }.isSuccess
    val b = listOf(1).let { "abc".substring(1) }.isEmpty()
    println(a)
    println(b)
    val c = runCatching { "abc".substring(1) }.getOrElse { "none" }
    println(c)
    val d = runCatching { "hello".substring(2) }.isSuccess
    println(d)
    println(runCatching { "abc".substring(9) }.getOrElse { "fail" })
}
