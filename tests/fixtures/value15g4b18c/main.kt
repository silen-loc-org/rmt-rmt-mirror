@JvmInline
value class Name(val value: String) {
    companion object {
        val BR = Name("br")
        val GZIP = Name("gzip")
    }
}

fun main() {
    println(Name.BR.value)
    println(Name.GZIP.value)
}
