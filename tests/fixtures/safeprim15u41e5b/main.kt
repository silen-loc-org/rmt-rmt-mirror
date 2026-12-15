fun z(d: Double?): String? = d?.toString()
fun ch(c: Char?): String = c?.toString() ?: "none"
fun bo(b: Boolean?): String = b?.toString() ?: "none"
fun lg(n: Long?): String? = n?.toString()
fun main() { println(z(1.5)); println(z(null)); println(ch('x')); println(ch(null)); println(bo(true)); println(bo(null)); println(lg(7L)); println(lg(null)) }
