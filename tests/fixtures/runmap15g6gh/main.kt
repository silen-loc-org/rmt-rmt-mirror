import java.util.Locale.ROOT

fun load(lines: List<String>): Map<String, String> =
    lines.flatMap { line ->
        line.split('\t')
            .filter { it.trim().isNotBlank() }
            .run {
                if (size != 2) throw RuntimeException("malformed [$line]")
                this[1].split(" ").map(String::trim).map { it.lowercase(ROOT) to this[0] }
            }
    }.toMap()

fun main() {
    println(load(listOf("a/b\tx y")))
}
