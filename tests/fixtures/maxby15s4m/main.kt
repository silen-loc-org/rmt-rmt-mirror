class Ck(val name: String, val path: String?)

fun pick(xs: List<Ck>, name: String): Ck? = xs.filter { it.name == name }.maxByOrNull {
    it.path?.length ?: 0
}
