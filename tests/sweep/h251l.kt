fun isPalindrome(s: String): Boolean {
    val cleaned = s.filter { it.isLetterOrDigit() }.lowercase()
    return cleaned == cleaned.reversed()
}

fun longestPalindromicSubstring(s: String): String {
    var best = ""
    for (center in s.indices) {
        for (even in listOf(false, true)) {
            var lo = center
            var hi = if (even) center + 1 else center
            while (lo >= 0 && hi < s.length && s[lo] == s[hi]) {
                lo--
                hi++
            }
            val candidate = s.substring(lo + 1, hi)
            if (candidate.length > best.length) best = candidate
        }
    }
    return best
}

fun anagramGroups(words: List<String>): List<List<String>> =
    words.groupBy { it.lowercase().toCharArray().sorted().joinToString("") }
        .values
        .filter { it.size > 1 }
        .map { it.sorted() }
        .sortedBy { it.first() }

fun rle(s: String): String {
    if (s.isEmpty()) return ""
    val sb = StringBuilder()
    var run = 1
    for (i in 1..s.length) {
        if (i < s.length && s[i] == s[i - 1]) {
            run++
        } else {
            sb.append(run).append(s[i - 1])
            run = 1
        }
    }
    return sb.toString()
}

fun unrle(s: String): String {
    val sb = StringBuilder()
    var count = 0
    for (c in s) {
        if (c.isDigit()) {
            count = count * 10 + (c - '0')
        } else {
            sb.append(c.toString().repeat(count))
            count = 0
        }
    }
    return sb.toString()
}

fun capitalizeWords(s: String): String =
    s.split(' ').filter { it.isNotEmpty() }.joinToString(" ") { w ->
        w.replaceFirstChar { if (it.isLowerCase()) it.titlecase() else it.toString() }
    }

fun vowelCount(s: String): Map<Char, Int> {
    val m = sortedMapOf<Char, Int>()
    for (c in s.lowercase()) {
        if (c in "aeiou") m[c] = m.getOrDefault(c, 0) + 1
    }
    return m
}

fun main() {
    val samples = listOf("A man, a plan, a canal: Panama", "hello", "No 'x' in Nixon", "")
    for (s in samples) println("'${s}' palindrome=${isPalindrome(s)}")
    println(longestPalindromicSubstring("forgeeksskeegfor"))
    println(longestPalindromicSubstring("abacdfgdcaba"))
    println(anagramGroups(listOf("listen", "silent", "enlist", "google", "gogole", "cat", "act", "dog")))
    val encoded = rle("aaabccddddde")
    println(encoded + " -> " + unrle(encoded))
    println(rle("") + "|" + rle("z"))
    println(unrle("12x3yz"))
    println(capitalizeWords("  the quick  brown fox "))
    println(vowelCount("Programming in Kotlin is fun"))
    val words = "to be or not to be".split(" ")
    println(words.groupingBy { it }.eachCount().toSortedMap())
    println(words.windowed(2).count { it[0] == it[1] })
    println("abcdef".chunked(4))
    println("kotlin".zip("nitlok").map { (a, b) -> if (a == b) '=' else '#' }.joinToString(""))
    println("Hello World".map { if (it.isUpperCase()) it.lowercaseChar() else it.uppercaseChar() }.joinToString(""))
    println("racecar".indices.filter { "racecar"[it] == 'r' })
    println(isPalindrome("12321") && !isPalindrome("12345"))
}
