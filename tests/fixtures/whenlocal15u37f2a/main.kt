fun main(args: Array<String>) {
    val src = "a+1 b"
    val out = mutableListOf<Char>()
    var i = 0
    while (i < src.length) {
        val c = src[i]
        when {
            c.isWhitespace() -> i++
            c.isDigit() -> {
                var v = 0
                v = v * 10 + (src[i] - '0')
                out.add(Char(v))
            }
            else -> throw IllegalStateException("x")
        }
        i++
    }
    println(out)
}
