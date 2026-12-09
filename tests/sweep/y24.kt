// Java interop: java.util collections, StringBuilder, Math, Integer.parseInt, and system properties.
import java.util.ArrayList
import java.util.HashMap
import java.util.TreeMap

fun parseOrDefault(s: String, fallback: Int): Int = try {
    Integer.parseInt(s)
} catch (e: NumberFormatException) {
    fallback
}

fun main() {
    val list = ArrayList<String>()
    list.add("kotlin")
    list.add("java")
    list += "jvm"
    println(list.size.toString() + " " + list[1].length)
    val counts = HashMap<String, Int>()
    for (w in "a b a c b a".split(" ")) counts[w] = (counts[w] ?: 0) + 1
    println(TreeMap(counts))
    val sb = StringBuilder()
    sb.append("x=").append(42).append(';').append(2.5)
    sb.insert(0, '[')
    println(sb.reverse().reverse().toString())
    println(sb.length)
    println(Math.max(3, 9) + Math.abs(-4) + Math.floorDiv(-7, 2))
    println(Math.sqrt(2.0).toString().take(6))
    println(parseOrDefault("123", 0) + parseOrDefault("x1", -5))
    val prop: String? = System.getProperty("rmt.sweep.nothing")
    println(prop ?: "unset")
    println(System.getProperty("rmt.sweep.nothing", "fallback-value"))
    val home = System.getProperty("file.separator")
    println(home.length)
    println(Integer.toBinaryString(10) + " " + Integer.toHexString(255))
    println(java.lang.Long.MAX_VALUE / 2)
    val arr = java.util.Arrays.asList(3, 1, 2)
    println(java.util.Collections.max(arr))
    println(arr.sorted())
    println(Character.isDigit('7') && Character.isLetter('q'))
}
