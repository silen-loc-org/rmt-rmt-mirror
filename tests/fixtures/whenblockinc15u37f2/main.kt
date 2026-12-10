fun main(args: Array<String>) {
    val src = "a+ b"
    val out = mutableListOf<Char>()
    var i = 0
    while (i < src.length) {
        val c = src[i]
        when {
            c.isWhitespace() -> i++
            c.isDigit() -> {
                out.add(c)
            }
            c in "+-" -> {
                out.add(c)
                i++
            }
            else -> throw IllegalStateException("x")
        }
    }
    println(out)
    var k = 0
    i = 0
    while (i < src.length) {
        val c = src[i]
        when {
            c.isWhitespace() -> k++
            c in "+-" -> {
                println(c)
                k++
            }
            else -> println("o")
        }
        i++
    }
    println(k)
}
