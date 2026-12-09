class QC(val priority: Double, val s: String)

fun inj(accept: List<QC>): String = accept.joinToString(", ") {
    it.s + it.priority
        .takeIf { priority -> priority < 1.0 }
        ?.toString()
        .orEmpty()
}

fun main() {
    println(inj(listOf(QC(0.5, "a"))))
}
