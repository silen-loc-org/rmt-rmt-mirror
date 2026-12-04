package p

fun f(l: List<String>) = l.first().trim()
fun g(l: List<String>) = l.first().uppercase()
fun h(l: List<String>) = l.first().length
fun k(l: List<String>): CharSequence = l.first().trim()
class CT(val value: String)
class G(types: Set<CT>) {
    private val mimes = types
        .map { it.value }
        .map { it.split(";").first() }
    fun has(s: String) = mimes.contains(s)
}
