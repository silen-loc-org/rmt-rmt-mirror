class QC(val priority: Double, val s: String, val nullable: Double?, val str: String?)

fun inj(accept: List<QC>): String = accept.joinToString(", ") {
    it.s + it.s
        .takeIf { p -> p.isNotEmpty() }
        ?.let { p -> "; q=$p" }
        .orEmpty()
}

fun main() {
    println(inj(listOf(QC(0.5, "a", 0.5, "b"))))
}
