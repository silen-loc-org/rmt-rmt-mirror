// Java interop with streams and Optional: collect to Java lists, Optional values, and platform types.
import java.util.Optional
import java.util.stream.Collectors

fun findUser(id: Int): Optional<String> =
    if (id == 1) Optional.of("ada") else Optional.empty()

fun main() {
    val words = listOf("delta", "alpha", "charlie", "bravo")
    val upper = words.stream().map { it.uppercase() }.collect(Collectors.toList())
    println(upper)
    val lengths = words.stream().mapToInt { it.length }.sum()
    println(lengths)
    val joined = words.stream().filter { it.length > 5 }.collect(Collectors.joining(", ", "<", ">"))
    println(joined)
    val grouped = words.stream().collect(Collectors.groupingBy { it.length })
    println(grouped.keys.sorted())
    val u1 = findUser(1)
    println(u1.isPresent)
    println(u1.get().length)
    println(findUser(2).orElse("nobody"))
    println(findUser(1).map { it.reversed() }.orElse("?"))
    val fromJava: String? = findUser(2).orElse(null)
    println(fromJava == null)
    val sorted = words.stream().sorted(Comparator.reverseOrder()).findFirst().get()
    println(sorted)
    val total = java.util.stream.IntStream.rangeClosed(1, 5).map { it * it }.sum()
    println(total)
    val opt: Optional<Int> = Optional.ofNullable(null)
    println(opt.isEmpty)
    println(words.stream().anyMatch { it.startsWith("c") })
    val counts = java.util.TreeMap<String, Int>()
    words.forEach { counts.merge(it.take(1), 1, Int::plus) }
    println(counts)
    val arr = words.toTypedArray()
    java.util.Arrays.sort(arr)
    println(arr.toList())
}
