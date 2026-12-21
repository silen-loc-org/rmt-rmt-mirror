fun assignSubstring(p: String?): String? {
    var t = p
    t = t?.substring(0)
    return t
}

fun assignLet(p: String?): String? {
    var t = p
    t = t?.let { it + "x" }
    return t
}

fun assignReplace(p: String?): String? {
    var t = p
    t = t?.replace("a", "b")
    return t
}

fun assignSubstringRange(p: String?): String? {
    var t = p
    t = t?.substring(1, 2)
    return t
}

fun assignSubstringParam(p: String?, i: Int): String? {
    var t = p
    t = t?.substring(i)
    return t
}

fun assignTimes(p: Int?): Int? {
    var counter = p
    counter = counter?.times(3)
    return counter
}

fun valueSubstring(p: String?): String? = p?.substring(0)

fun valueSubstringRange(p: String?): String? = p?.substring(1, 2)

fun valueReplace(p: String?): String? = p?.replace("a", "b")

fun valueLet(p: String?): String? = p?.let { it + "x" }

fun smartCastLength(p: String?): Int? {
    if (p == null) return null
    return p?.length
}

fun smartCastTimes(p: Int?): Int? {
    if (p != null) return p?.times(3)
    return null
}

fun main() {
    println(assignSubstring("abc"))
    println(assignLet("abc"))
    println(assignReplace("abc"))
    println(assignSubstringRange("abc"))
    println(assignSubstringParam("abc", 1))
    println(assignTimes(4))
    println(valueSubstring("abc"))
    println(valueSubstringRange("abc"))
    println(valueReplace("abc"))
    println(valueLet("abc"))
    println(smartCastLength("abcd"))
    println(smartCastTimes(5))
    println(assignSubstring(null))
    println(assignTimes(null))
    println(smartCastLength(null))
}
