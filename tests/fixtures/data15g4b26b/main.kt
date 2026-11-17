class Tag(val text: String)

data class Mixed(val a: Int?, val b: String?, val c: Double?, val d: Boolean?, val e: Tag?, val f: Tag, val g: Short?)

fun main(args: Array<String>) {
    println(Mixed(1, null, null, true, null, Tag("x"), null).hashCode())
}
